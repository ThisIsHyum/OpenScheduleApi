package service

import (
	"context"

	"github.com/ThisIsHyum/OpenScheduleApi/internal/domain"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/dto"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/dto/mapper"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/filters"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/repository"
)

type ScheduleService struct {
	scheduleRepo repository.ScheduleRepo
	callRepo     repository.CallRepo
	campusRepo   repository.CampusRepo
	collegeRepo  repository.CollegeRepo
}

func NewScheduleService(
	scheduleRepo repository.ScheduleRepo,
	callRepo repository.CallRepo,
	collegeRepo repository.CollegeRepo,
	campusRepo repository.CampusRepo,
) *ScheduleService {
	return &ScheduleService{
		scheduleRepo: scheduleRepo,
		callRepo:     callRepo,
		collegeRepo:  collegeRepo,
		campusRepo:   campusRepo,
	}
}

func (s *ScheduleService) GetSchedulesByCollegeID(ctx context.Context, collegeID uint, filter filters.ScheduleFilter) ([]dto.ScheduleResponse, error) {
	lessons, replaces, err := s.scheduleRepo.GetByCollegeID(ctx, collegeID, filter)
	if err != nil {
		return nil, err
	}
	calls, err := s.callRepo.GetByCollegeID(ctx, collegeID)
	if err != nil {
		return nil, err
	}
	return mapper.NewSchedules(lessons, replaces, calls), nil
}

func (s *ScheduleService) GetSchedulesByCampusID(ctx context.Context, campusID uint, filter filters.ScheduleFilter) ([]dto.ScheduleResponse, error) {
	lessons, replaces, err := s.scheduleRepo.GetByCampusID(ctx, campusID, filter)
	if err != nil {
		return nil, err
	}
	calls, err := s.getCallsByCampus(ctx, campusID)
	if err != nil {
		return nil, err
	}
	return mapper.NewSchedules(lessons, replaces, calls), nil
}

func (s *ScheduleService) GetSchedulesByGroupID(ctx context.Context, groupID uint, filter filters.ScheduleFilter) ([]dto.ScheduleResponse, error) {
	lessons, replaces, err := s.scheduleRepo.GetByGroupID(ctx, groupID, filter)
	if err != nil {
		return nil, err
	}
	calls, err := s.getCallsByGroup(ctx, groupID)
	if err != nil {
		return nil, err
	}
	return mapper.NewSchedules(lessons, replaces, calls), nil
}

func (s *ScheduleService) getCallsByCampus(ctx context.Context, campusID uint) ([]domain.Call, error) {
	campus, err := s.campusRepo.GetByID(ctx, campusID)
	if err != nil {
		return nil, err
	}
	return s.callRepo.GetByCollegeID(ctx, campus.CollegeID)
}

func (s *ScheduleService) getCallsByGroup(ctx context.Context, groupID uint) ([]domain.Call, error) {
	college, err := s.collegeRepo.GetByGroupID(ctx, groupID)
	if err != nil {
		return nil, err
	}
	return s.callRepo.GetByCollegeID(ctx, college.ID)
}
